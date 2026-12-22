// SPDX-License-Identifier: GPL-3.0-only
//! Streaming RIFF WAVE sample I/O. All counts are interleaved unless
//! explicitly expressed in frames. Handle errors and finalize explicitly.
#![forbid(unsafe_code)]
use std::io::{self, Read, Seek, SeekFrom, Write};
mod fmt;
use fmt::{format, header, parse};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SampleFormat {
    Int,
    Float,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WavSpec {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub sample_format: SampleFormat,
}
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Format,
    Unsupported,
    Limit,
    WrongSampleFormat,
    OutOfRange,
    IncompleteFrame,
    Failed,
}
impl From<io::Error> for Error {
    fn from(x: io::Error) -> Self {
        Self::Io(x)
    }
}
pub type Result<T> = std::result::Result<T, Error>;

mod sealed {
    pub trait Sealed {}
    impl Sealed for i32 {}
    impl Sealed for i16 {}
    impl Sealed for i8 {}
    impl Sealed for f32 {}
}
pub trait Sample: sealed::Sealed + Sized {
    fn encode(self, spec: WavSpec) -> Result<u32>;
    fn decode(word: u32, spec: WavSpec) -> Result<Self>;
}
macro_rules! integer {
    ($ty:ty) => {
        impl Sample for $ty {
            fn encode(self, spec: WavSpec) -> Result<u32> {
                if spec.sample_format != SampleFormat::Int {
                    return Err(Error::WrongSampleFormat);
                }
                wave_pcm::encode(spec.bits_per_sample, self as i32 as u32).ok_or(Error::OutOfRange)
            }
            fn decode(word: u32, spec: WavSpec) -> Result<Self> {
                if spec.sample_format != SampleFormat::Int {
                    return Err(Error::WrongSampleFormat);
                }
                if spec.bits_per_sample as u32 > Self::BITS {
                    return Err(Error::OutOfRange);
                }
                let x = wave_pcm::decode(spec.bits_per_sample, word).ok_or(Error::Format)?;
                Ok(x as i32 as Self)
            }
        }
    };
}
integer!(i8);
integer!(i16);
integer!(i32);
impl Sample for f32 {
    fn encode(self, spec: WavSpec) -> Result<u32> {
        if spec.sample_format != SampleFormat::Float || spec.bits_per_sample != 32 {
            return Err(Error::WrongSampleFormat);
        }
        Ok(self.to_bits())
    }
    fn decode(word: u32, spec: WavSpec) -> Result<Self> {
        if spec.sample_format != SampleFormat::Float || spec.bits_per_sample != 32 {
            return Err(Error::WrongSampleFormat);
        }
        Ok(Self::from_bits(word))
    }
}
pub struct WavReader<R> {
    inner: R,
    spec: WavSpec,
    count: u32,
    index: u32,
    failed: bool,
}
impl<R: Read> WavReader<R> {
    pub fn new(inner: R) -> Result<Self> {
        Self::with_limits(inner, u32::MAX, u32::MAX)
    }
    /// Cap the entire pre-data prefix and the byte length of the sample payload.
    pub fn with_limits(mut inner: R, max_header: u32, max_data: u32) -> Result<Self> {
        let (spec, count) = parse(&mut inner, max_header, max_data)?;
        Ok(Self {
            inner,
            spec,
            count,
            index: 0,
            failed: false,
        })
    }
    pub fn spec(&self) -> WavSpec {
        self.spec
    }
    pub fn len(&self) -> u32 {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
    pub fn duration(&self) -> u32 {
        self.count / self.spec.channels as u32
    }
    pub fn into_inner(self) -> R {
        self.inner
    }
    pub fn samples<S: Sample>(&mut self) -> impl Iterator<Item = Result<S>> + '_ {
        std::iter::from_fn(move || {
            if self.index == self.count || self.failed {
                return None;
            }
            let mut b = [0; 4];
            let n = self.spec.bits_per_sample as usize / 8;
            if let Err(e) = self.inner.read_exact(&mut b[..n]) {
                self.failed = true;
                return Some(Err(e.into()));
            }
            self.index += 1;
            Some(S::decode(
                wave_word::word(b[0], b[1], b[2], b[3]),
                self.spec,
            ))
        })
    }
}
impl<R: Read + Seek> WavReader<R> {
    /// Seek to a frame relative to the start of this member's data.
    pub fn seek(&mut self, frame: u32) -> Result<()> {
        if self.failed {
            return Err(Error::Failed);
        }
        let i =
            wave_cursor::seek(frame, self.spec.channels, self.count).ok_or(Error::OutOfRange)?;
        let delta = (i as i64 - self.index as i64) * (self.spec.bits_per_sample as i64 / 8);
        self.failed = true;
        self.inner.seek(SeekFrom::Current(delta))?;
        self.index = i;
        self.failed = false;
        Ok(())
    }
}

pub struct WavWriter<W> {
    inner: W,
    spec: WavSpec,
    start: u64,
    wide: bool,
    align: u16,
    bytes: u32,
    limit: u32,
    failed: bool,
}
impl<W: Write + Seek> WavWriter<W> {
    pub fn new(inner: W, spec: WavSpec) -> Result<Self> {
        Self::with_limit(inner, spec, u32::MAX)
    }
    pub fn with_limit(mut inner: W, spec: WavSpec, limit: u32) -> Result<Self> {
        let (align, rate) = format(spec)?;
        let wide = spec.channels > 2 || spec.bits_per_sample > 16;
        let start = inner.stream_position()?;
        let prefix = if wide { 68 } else { 44 };
        let room = u64::MAX
            .checked_sub(start)
            .and_then(|v| v.checked_sub(prefix))
            .ok_or(Error::Limit)?;
        let room = room.min(u64::from(u32::MAX) - (prefix - 8));
        let cap = limit.min((room - room % 2) as u32);
        header(&mut inner, spec, wide, align, rate)?;
        Ok(Self {
            inner,
            spec,
            start,
            wide,
            align,
            bytes: 0,
            limit: cap,
            failed: false,
        })
    }
    pub fn spec(&self) -> WavSpec {
        self.spec
    }
    pub fn len(&self) -> u32 {
        self.bytes / (self.spec.bits_per_sample as u32 / 8)
    }
    pub fn is_empty(&self) -> bool {
        self.bytes == 0
    }
    pub fn duration(&self) -> u32 {
        self.bytes / self.align as u32
    }
    pub fn write_sample<S: Sample>(&mut self, sample: S) -> Result<()> {
        if self.failed {
            return Err(Error::Failed);
        }
        let n = self.spec.bits_per_sample as u32 / 8;
        let next = wave_cursor::grow(self.bytes, self.limit, n).ok_or(Error::Limit)?;
        let (a, b, c, d) = wave_word::pack(sample.encode(self.spec)?);
        self.failed = true;
        self.inner.write_all(&[a, b, c, d][..n as usize])?;
        self.bytes = next;
        self.failed = false;
        Ok(())
    }
    /// Patch sizes only for complete frames. A failed sink may contain partial bytes.
    pub fn finalize(mut self) -> Result<W> {
        if self.failed {
            return Err(Error::Failed);
        }
        let len =
            wave_layout::finish(self.bytes, self.align, self.wide).ok_or(Error::IncompleteFrame)?;
        if self.bytes % 2 == 1 {
            self.inner.write_all(&[0])?;
        }
        self.inner.seek(SeekFrom::Start(self.start + 4))?;
        self.inner.write_all(&len.to_le_bytes())?;
        self.inner.seek(SeekFrom::Start(
            self.start + if self.wide { 64 } else { 40 },
        ))?;
        self.inner.write_all(&self.bytes.to_le_bytes())?;
        self.inner
            .seek(SeekFrom::Start(self.start + 8 + u64::from(len)))?;
        self.inner.flush()?;
        Ok(self.inner)
    }
}
