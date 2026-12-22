# Third-party material

The implementation, models, examples and synthetic fixture generator are under
[GPL-3.0-only](LICENSE). No sound recordings or upstream source files are bundled.

The comparison program uses [Hound 3.5.1](https://crates.io/crates/hound/3.5.1)
by Ruud van Asseldonk and contributors under Apache-2.0. Cargo retrieves it
for the tests at the [locked checksum](tests/oracle/Cargo.lock).
Rattle comes from a separate [compiler checkout](https://github.com/anthropics/rattle).
Consult the corresponding distributions for their licenses.

Format references include the [McGill WAVE notes](https://www.mmsp.ece.mcgill.ca/Documents/AudioFormats/WAVE/WAVE.html)
and Microsoft's [WAVEFORMATEXTENSIBLE layout](https://learn.microsoft.com/en-us/windows/win32/api/mmreg/ns-mmreg-waveformatextensible).
