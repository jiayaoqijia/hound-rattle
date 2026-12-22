// SPDX-License-Identifier: GPL-3.0-only
use hound::{Error, SampleFormat, WavReader, WavSpec, WavWriter};
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};

struct Chunks<T>(T, usize);
impl<T: Read> Read for Chunks<T> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = b.len().min(self.1);
        self.0.read(&mut b[..n])
    }
}
impl<T: Write> Write for Chunks<T> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.write(&b[..b.len().min(self.1)])
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
impl<T: Seek> Seek for Chunks<T> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.0.seek(pos)
    }
}

struct NoSeek(Cursor<Vec<u8>>);
impl Read for NoSeek {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.read(b)
    }
}
impl Seek for NoSeek {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        Err(io::ErrorKind::Other.into())
    }
}
fn checks() {
    assert_eq!(wave_cursor::seek(u32::MAX, 1, u32::MAX), Some(u32::MAX));
    assert_eq!(wave_cursor::seek(u32::MAX, 2, u32::MAX), None);
    assert_eq!(wave_cursor::seek(0, 0, 0), None);
    assert!(wave_cursor::ready(9, 1, 1, 1));
    assert!(!wave_cursor::ready(u32::MAX, u32::MAX, u32::MAX, 1));
    assert!(!wave_cursor::ready(16, 7, 7, 2));
    assert_eq!(wave_cursor::grow(u32::MAX - 3, u32::MAX, 4), None);
    assert_eq!(wave_cursor::grow(u32::MAX - 4, u32::MAX, 4), Some(u32::MAX));
    for code in 0..65536u32 {
        assert_eq!(
            wave_pcm::decode(16, code).unwrap(),
            code as i16 as i32 as u32
        );
        assert_eq!(wave_pcm::encode(16, code as i16 as i32 as u32), Some(code));
        if code < 256 {
            let x = (code as i32 - 128) as u32;
            assert_eq!(wave_pcm::decode(8, code), Some(x));
            assert_eq!(wave_pcm::encode(8, x), Some(code));
        }
        let word = (code << 16) | (65535 - code);
        let (a, b, c, d) = wave_word::pack(word);
        assert_eq!([a, b, c, d], word.to_le_bytes());
        assert_eq!(wave_word::word(a, b, c, d), word);
    }
    for (bits, min, max) in [(8, -128, 127), (16, -32768, 32767), (24, -8388608, 8388607)] {
        assert!(wave_pcm::encode(bits, min as u32).is_some());
        assert!(wave_pcm::encode(bits, max as u32).is_some());
        assert!(wave_pcm::encode(bits, (min - 1) as u32).is_none());
        assert!(wave_pcm::encode(bits, (max + 1) as u32).is_none());
        assert_eq!(wave_pcm::decode(bits, 1 << bits), None);
    }
    assert_eq!(
        wave_layout::layout(21845, 65537, 24, false),
        Some((65535, u32::MAX))
    );
    assert_eq!(wave_layout::layout(21846, 1, 24, false), None);
    assert_eq!(
        wave_layout::layout(1, u32::MAX, 8, false),
        Some((1, u32::MAX))
    );
    assert_eq!(wave_layout::layout(2, u32::MAX, 8, false), None);
    assert_eq!(wave_layout::layout(1, 8000, 16, true), None);
    assert_eq!(
        wave_layout::finish(u32::MAX - 37, 1, false),
        Some(u32::MAX - 1)
    );
    assert_eq!(wave_layout::finish(u32::MAX - 36, 1, false), None);
    assert_eq!(
        wave_layout::finish(u32::MAX - 61, 2, true),
        Some(u32::MAX - 1)
    );
    assert_eq!(wave_layout::finish(5, 2, false), None);
    assert_eq!(wave_layout::chunk(11, 3), None);
    assert_eq!(wave_layout::chunk(12, 3), Some(0));
}
fn malformed() {
    let spec = WavSpec {
        sample_rate: 8000,
        channels: 1,
        bits_per_sample: 8,
        sample_format: SampleFormat::Int,
    };
    let mut w = WavWriter::with_limit(Cursor::new(Vec::new()), spec, 1).unwrap();
    assert!(matches!(w.write_sample(128i32), Err(Error::OutOfRange)));
    assert!(matches!(
        w.write_sample(1.0f32),
        Err(Error::WrongSampleFormat)
    ));
    w.write_sample(-128i8).unwrap();
    assert!(matches!(w.write_sample(1i8), Err(Error::Limit)));
    let bytes = w.finalize().unwrap().into_inner();
    let mut broken = WavWriter::new(
        Cursor::new([0u8; 45]),
        WavSpec {
            bits_per_sample: 16,
            ..spec
        },
    )
    .unwrap();
    assert!(broken.write_sample(12i16).is_err());
    assert_eq!(broken.len(), 0);
    assert!(matches!(broken.write_sample(0i16), Err(Error::Failed)));
    assert!(matches!(broken.finalize(), Err(Error::Failed)));
    let mut bad_seek = WavReader::new(NoSeek(Cursor::new(bytes.clone()))).unwrap();
    assert!(bad_seek.seek(1).is_err());
    assert!(matches!(bad_seek.seek(0), Err(Error::Failed)));
    assert!(bad_seek.samples::<i8>().next().is_none());
    let mut unpadded = WavReader::new(Cursor::new(bytes.clone())).unwrap();
    assert_eq!(unpadded.samples::<i8>().next().unwrap().unwrap(), -128);
    assert!(unpadded.samples::<i8>().next().is_none());
    assert_eq!(unpadded.into_inner().position(), 45);
    let mut packed = WavWriter::new(
        Cursor::new(Vec::new()),
        WavSpec {
            channels: 2,
            bits_per_sample: 24,
            ..spec
        },
    )
    .unwrap();
    for n in [-1i32, 81, 42, -141] {
        packed.write_sample(n).unwrap();
    }
    let wide = packed.finalize().unwrap().into_inner();
    for offset in [36, 38, 44, 48, 59] {
        let mut bad = wide.clone();
        bad[offset] ^= 1;
        assert!(WavReader::new(&bad[..]).is_err());
    }
    let mut wide_reader = WavReader::new(Cursor::new(wide)).unwrap();
    assert!(matches!(
        wide_reader.samples::<i16>().next().unwrap(),
        Err(Error::OutOfRange)
    ));
    assert_eq!(wide_reader.samples::<i32>().next().unwrap().unwrap(), 81);
    assert_eq!(wide_reader.samples::<i32>().next().unwrap().unwrap(), 42);
    wide_reader.seek(wide_reader.duration()).unwrap();
    assert!(wide_reader.samples::<i32>().next().is_none());
    wide_reader.seek(0).unwrap();
    assert_eq!(wide_reader.samples::<i32>().next().unwrap().unwrap(), -1);
    assert_eq!(bytes.len(), 46);
    assert_eq!(&bytes[44..], [0, 0]);
    assert!(matches!(
        WavReader::with_limits(&bytes[..], 43, 1),
        Err(Error::Limit)
    ));
    assert!(matches!(
        WavReader::with_limits(&bytes[..], 44, 0),
        Err(Error::Limit)
    ));
    for end in 0..44 {
        assert!(WavReader::new(&bytes[..end]).is_err());
    }
    let mut r = WavReader::new(&bytes[..44]).unwrap();
    let mut it = r.samples::<i32>();
    assert!(it.next().unwrap().is_err());
    assert!(it.next().is_none());
    for off in [0, 4, 8, 12, 16, 20, 22, 24, 28, 32, 34, 36, 43] {
        let mut bad = bytes.clone();
        bad[off] ^= 128;
        if off == 4 {
            bad[4] = 0;
        }
        assert!(WavReader::new(&bad[..]).is_err(), "{off}");
    }
    let mut junk = bytes.clone();
    junk.splice(12..12, *b"JUNK\x03\0\0\0abc\0");
    junk[4] += 12;
    assert!(matches!(
        WavReader::with_limits(&junk[..], 55, 1),
        Err(Error::Limit)
    ));
    let mut r = WavReader::with_limits(&junk[..], 56, 1).unwrap();
    assert_eq!(r.samples::<i8>().next().unwrap().unwrap(), -128);
    let mut w = WavWriter::new(
        Cursor::new(Vec::new()),
        WavSpec {
            channels: 2,
            ..spec
        },
    )
    .unwrap();
    w.write_sample(0i16).unwrap();
    assert!(matches!(w.finalize(), Err(Error::IncompleteFrame)));
}
fn next(xs: &mut &[u8]) -> u32 {
    let (a, b) = xs.split_at(4);
    *xs = b;
    u32::from_le_bytes(a.try_into().unwrap())
}
fn main() {
    checks();
    malformed();
    let file = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut data = file.as_slice();
    let mut emitted = Vec::new();
    let mut count = 0;
    let mut odd = 0;
    while !data.is_empty() {
        let spec = WavSpec {
            channels: next(&mut data) as u16,
            sample_rate: next(&mut data),
            bits_per_sample: next(&mut data) as u16,
            sample_format: if next(&mut data) == 1 {
                SampleFormat::Float
            } else {
                SampleFormat::Int
            },
        };
        let n = next(&mut data) as usize;
        let size = next(&mut data) as usize;
        let samples: Vec<_> = (0..n).map(|_| next(&mut data)).collect();
        let (wire, more) = data.split_at(size);
        data = more;
        let float = spec.sample_format == SampleFormat::Float;
        let channels = spec.channels as usize;
        for chunk in [1, 3, 17, 4096] {
            let mut r = WavReader::new(Chunks(Cursor::new(wire), chunk)).unwrap();
            assert_eq!(r.spec(), spec);
            assert_eq!(r.len() as usize, n);
            assert_eq!(r.duration() as usize, n / channels);
            if float {
                assert!(r
                    .samples::<f32>()
                    .map(|v| v.unwrap().to_bits())
                    .eq(samples.iter().copied()));
            } else {
                assert!(r
                    .samples::<i32>()
                    .map(|v| v.unwrap() as u32)
                    .eq(samples.iter().copied()));
            }
            let mid = r.duration() / 2;
            r.seek(mid).unwrap();
            assert!(r.seek(r.duration() + 1).is_err());
            if n > 0 {
                let got = if float {
                    r.samples::<f32>().next().unwrap().unwrap().to_bits()
                } else {
                    r.samples::<i32>().next().unwrap().unwrap() as u32
                };
                assert_eq!(got, samples[mid as usize * channels]);
            }
            r.seek(0).unwrap();
        }
        let mut dest = Cursor::new(vec![23; 3]);
        dest.set_position(3);
        let mut w = WavWriter::new(Chunks(dest, 1), spec).unwrap();
        for &v in &samples {
            if float {
                w.write_sample(f32::from_bits(v)).unwrap()
            } else {
                w.write_sample(v as i32).unwrap()
            }
        }
        assert_eq!(w.len() as usize, n);
        let file = w.finalize().unwrap().0;
        assert_eq!(file.position() as usize, file.get_ref().len());
        let b = file.into_inner();
        assert_eq!(&b[..3], &[23; 3]);
        let ours = &b[3..];
        if wire.len() % 2 == 0 {
            assert_eq!(ours, wire);
        } else {
            odd += 1;
            assert_eq!(ours.len(), wire.len() + 1);
            assert_eq!(ours[wire.len()], 0);
            assert_eq!(&ours[8..wire.len()], &wire[8..]);
            assert_eq!(
                u32::from_le_bytes(ours[4..8].try_into().unwrap()) as usize + 8,
                ours.len()
            );
        }
        emitted.extend_from_slice(&(ours.len() as u32).to_le_bytes());
        emitted.extend_from_slice(ours);
        count += 1;
    }
    assert_eq!(count, 750);
    assert!(odd > 0);
    std::fs::write(std::env::args().nth(2).unwrap(), emitted).unwrap();
    println!(
        "{} short-read schedules, {odd} padded odd members",
        count * 4
    );
    println!("{count} passed, 0 failed");
}
