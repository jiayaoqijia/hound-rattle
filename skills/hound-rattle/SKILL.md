---
name: hound-rattle
description: Read or write incremental WAV samples, check PCM conversions and review RIFF sizes, padding and seek boundaries in Rattle.
license: GPL-3.0-only
---

# WAVE sample I/O

Read the [API](../../README.md), [proof boundaries](../../SOUNDNESS.md)
and [security guidance](../../SECURITY.md). This unaudited preview works
on interleaved PCM and 32-bit IEEE float. Use generated test audio only.

1. Select `//wave_pcm` for integer conversion or `//hound` for the Rust
   adapter. For an external module, prefix the label with `@hound_rattle`.
2. Bound the header and payload in bytes using `WavReader::with_limits`.
   Inspect the spec before choosing `samples::<i32>()` or `samples::<f32>()`.
   Propagate every error. Seek in frames. Length counts interleaved samples.
3. Use `WavWriter::with_limit` on a seekable destination. Write complete
   frames in channel order and propagate errors from `finalize()`. Discard
   output on failure. Expect padding on odd payloads.
4. To change a proved operation, read its AnTT model first. Keep the
   contract, add boundary cases and run the whole Linux build and both
   locked comparison directions from the README. State the tested scope
   of stream parsing, external I/O and finalization explicitly.
