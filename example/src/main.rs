// SPDX-License-Identifier: GPL-3.0-only
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use std::io::Cursor;
fn main() {
    let spec = WavSpec {
        sample_rate: 48000,
        channels: 2,
        bits_per_sample: 24,
        sample_format: SampleFormat::Int,
    };
    let mut w = WavWriter::new(Cursor::new(Vec::new()), spec).unwrap();
    for x in [0i32, 0, -8388608, 8388607, 1, -1] {
        w.write_sample(x).unwrap();
    }
    let mut file = w.finalize().unwrap();
    file.set_position(0);
    let mut r = WavReader::new(file).unwrap();
    r.seek(1).unwrap();
    let samples: Vec<_> = r.samples::<i32>().take(2).map(Result::unwrap).collect();
    assert_eq!(samples, [-8388608, 8388607]);
    println!("Frame 1 of {} at 48 kHz: {samples:?}", r.duration());
}
