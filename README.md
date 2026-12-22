<img src="docs/logo.svg" width="88" alt="Two waveforms">

# hound-rattle

Read and write interleaved WAVE samples one at a time. Rattle checks integer
conversion, byte order, size calculations and frame offsets. A Rust adapter
handles blocking streams. This is a partial port of
[Hound 3.5.1](https://crates.io/crates/hound/3.5.1) with a distinct API.

**Unaudited research preview.** Use synthetic data. The parser and writer are
tested, with no end-to-end proof. No playback, compression, RF64, resampling,
append mode, metadata preservation or support for differing valid and container
bit depths. See [security guidance](SECURITY.md).

## Working with samples

Use `//hound` for streaming. Create a `WavReader::with_limits(source, header_bytes, data_bytes)`
over a `Read` source. Inspect `spec()` before choosing `samples::<i32>()` for PCM or
`samples::<f32>()` for float. Handle each result. A type error consumes the
sample. A read or seek failure stops iteration. The underlying reader returned
by `into_inner()` may still point at padding or trailing chunks.

The [example](example/src/main.rs) writes three stereo frames at 48 kHz.
Seeking to frame 1 selects samples 2 and 3, the minimum and maximum signed
24-bit integers. `len()` counts individual samples. `duration()` counts whole
frames. Seeking needs `Read + Seek` and accepts the end position.

```mermaid
flowchart LR
  R[Read] --> H[RIFF and fmt]
  H --> D[First data chunk]
  D --> W[Little-endian word]
  W --> S[PCM or float sample]
  S --> I[Interleaved frames]
```

To write, pass a seekable sink, a `WavSpec` and a data byte cap to
`WavWriter::with_limit`. Call `write_sample` in channel order.
`finalize()` checks frame alignment, pads an odd payload, patches both sizes,
flushes and returns the sink at the end of the member. Dropping the writer
does not finalize it. Discard partially written data after I/O errors.

| Wire format | Sample type | Behavior |
|---|---|---|
| Unsigned 8-bit PCM | `i8`, `i16`, `i32` | Silence is byte 128 |
| Signed 16-bit PCM | `i16`, `i32` | Sign extension on read |
| Signed 24-bit packed or 32-bit PCM | `i32` | No clipping or normalization |
| IEEE binary32 | `f32` | Raw bits, including nonfinite values |

Writes also accept narrower integer types when the value fits. The reader
checks stride and byte rate, skips unknown padded chunks before the first
`data` and requires one preceding `fmt ` chunk. An odd payload may end exactly
at the declared RIFF boundary without a pad for compatibility with Hound.
The writer uses extensible headers above two channels or 16 bits, sets the
low channel mask bits through 18 channels and uses zero above that. It emits
no `fact` chunk. Some readers require one for float. Speaker positions and
trailing content are outside this profile.

## Quick start

Use x86-64 Linux, Bazel 9.4.0, Rust with Cargo and a working
[Rattle checkout](https://github.com/anthropics/rattle/tree/3237c1496)
at `../rattle`. The [module](MODULE.bazel) expects its compiler module in
`../rattle/rattle`. Run from this repository.

```bash
bazel build //...
bazel-bin/example/example
mkdir -p build
cargo run --locked --manifest-path tests/oracle/Cargo.toml >build/fixtures
bazel-bin/tests/vector_test/vector_test build/fixtures build/encoded
cargo run --locked --manifest-path tests/oracle/Cargo.toml -- check <build/encoded
```

## Formal verification

| Rattle target | Checked against an AnTT model |
|---|---|
| [wave_pcm](wave_pcm/src/lib.rt) | Integer range checks, signed extension and both inverse laws on accepted words and samples |
| [wave_word](wave_word/src/lib.rt) | Reversible assembly and disassembly of four little-endian bytes |
| [wave_layout](wave_layout/src/lib.rt) | Width, stride, byte rate, padded chunk budget and final RIFF size |
| [wave_cursor](wave_cursor/src/lib.rt) | Payload admission, frame to sample offsets and bounded growth of the write count |

Ten [deliberate changes](evidence/controls.tsv) left open return goals.
See [soundness and limits](SOUNDNESS.md) for what the build establishes.

## Comparisons

The [reference](tests/oracle/src/main.rs) generates 750 WAV members across
five formats, five channel counts, ten frame counts and three sample rates.
The [test](tests/vector_test/src/main.rs) reads them with four chunk sizes,
seeks and compares samples, then writes through a one-byte sink. The upstream
reader checks all emitted members. Tests also exercise all 8-bit and 16-bit
codes, short headers, interrupted frames, I/O errors and byte limits.

[Contributing](CONTRIBUTING.md) · [Third-party material](THIRD_PARTY.md) ·
[GPL-3.0-only](LICENSE)
