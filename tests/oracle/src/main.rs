// SPDX-License-Identifier: GPL-3.0-only
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use std::io::{self, Cursor, Read, Write};

fn inputs(mut each: impl FnMut(WavSpec, &[u32])) {
    for (bits, format) in [
        (8, SampleFormat::Int),
        (16, SampleFormat::Int),
        (24, SampleFormat::Int),
        (32, SampleFormat::Int),
        (32, SampleFormat::Float),
    ] {
        for channels in [1, 2, 3, 6, 8] {
            for frames in [0, 1, 2, 3, 7, 16, 63, 256, 257, 1024] {
                for sample_rate in [8000, 44100, 96000] {
                    let spec = WavSpec {
                        channels,
                        sample_rate,
                        bits_per_sample: bits,
                        sample_format: format,
                    };
                    let mut seed = 0xf100ca7eu32;
                    let samples: Vec<_> = (0..frames * channels as usize)
                        .map(|i| {
                            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                            let v = [
                                0,
                                0x80000000,
                                0x7fffffff,
                                u32::MAX,
                                1,
                                0xff800000,
                                0x7f800000,
                                0x7fc00123,
                            ]
                            .get(i)
                            .copied()
                            .unwrap_or(seed);
                            if format == SampleFormat::Float {
                                v
                            } else {
                                ((v as i32) >> (32 - bits)) as u32
                            }
                        })
                        .collect();
                    each(spec, &samples);
                }
            }
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("check") {
        let mut input = io::BufReader::new(io::stdin().lock());
        let mut count = 0;
        inputs(|spec, samples| {
            let mut len = [0; 4];
            input.read_exact(&mut len).unwrap();
            let mut bytes = vec![0; u32::from_le_bytes(len) as usize];
            input.read_exact(&mut bytes).unwrap();
            let mut reader = WavReader::new(&bytes[..]).unwrap();
            assert_eq!(reader.spec(), spec);
            assert_eq!(reader.len() as usize, samples.len());
            if spec.sample_format == SampleFormat::Float {
                assert!(reader
                    .samples::<f32>()
                    .map(|v| v.unwrap().to_bits())
                    .eq(samples.iter().copied()));
            } else {
                assert!(reader
                    .samples::<i32>()
                    .map(|v| v.unwrap() as u32)
                    .eq(samples.iter().copied()));
            }
            count += 1;
        });
        assert_eq!(input.read(&mut [0]).unwrap(), 0);
        assert_eq!(count, 750);
        println!("upstream read back {count} outputs");
    } else {
        let mut out = io::BufWriter::new(io::stdout().lock());
        inputs(|spec, samples| {
            let mut file = Cursor::new(Vec::new());
            let mut writer = WavWriter::new(&mut file, spec).unwrap();
            for &v in samples {
                if spec.sample_format == SampleFormat::Float {
                    writer.write_sample(f32::from_bits(v)).unwrap()
                } else {
                    writer.write_sample(v as i32).unwrap()
                }
            }
            writer.finalize().unwrap();
            let bytes = file.into_inner();
            for n in [
                spec.channels as u32,
                spec.sample_rate,
                spec.bits_per_sample as u32,
                (spec.sample_format == SampleFormat::Float) as u32,
                samples.len() as u32,
                bytes.len() as u32,
            ] {
                out.write_all(&n.to_le_bytes()).unwrap();
            }
            for &v in samples {
                out.write_all(&v.to_le_bytes()).unwrap();
            }
            out.write_all(&bytes).unwrap();
        });
        out.flush().unwrap();
    }
}
