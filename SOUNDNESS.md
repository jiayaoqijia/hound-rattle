# Soundness boundary

The theorem statements cover total functions for x86-64 Linux. They relate
the Rattle code to mathematical models written in AnTT. A successful
`bazel build //...` checks the contracts. Read the model beside the
implementation when assessing what that means for a WAVE file.

| Model | Scope |
|---|---|
| [PCM](wave_pcm/specs) | A signed sample travels as its 32-bit two's-complement bit pattern. The portable model biases 8-bit data by 128 and uses signed 16, 24 and 32-bit domains otherwise. Successful encoding and decoding are mutually inverse within those domains. |
| [Word](wave_word/specs) | Packing and assembling four octets are inverse total functions in little-endian order. This is integer arithmetic, including when the bits represent a float. |
| [Layout](wave_layout/specs) | Compute the width of one channel sample. Accept a nonzero frame stride and byte rate only if the two values fit their fields. Account for the eight-byte chunk header and any pad. Accept whole-frame final sizes that fit the outer length field. |
| [Cursor](wave_cursor/specs) | Check a declared data interval against remaining space, cap and stride. Bound the interleaved index by the supplied sample count. Grow the output count by one to four bytes only within the supplied cap. |

For instance, 24-bit stereo has a six-byte frame. A successful offset at
frame 5 is sample 10. The adapter multiplies the displacement in samples
by three and asks the underlying stream to seek. The offset calculation
has a theorem. The adapter's multiplication, stream position and effects
of the seek are tested.

```mermaid
flowchart TB
    API[Rust stream and sample API] --> A[Header parsing and I/O]
    A --> B[Layout and cursor arithmetic]
    API --> C[Integer and float representation]
    C --> D[Word and PCM conversions]
    B --> E[AnTT models]
    D --> E
```

## Tested behavior

Rust reads fields, chooses the correct model inputs, dispatches the format,
manages errors, positions the cursor and finalizes headers. Tests compare
bytes and sample values with Hound 3.5.1. When Hound omits a final odd pad,
the writer here appends zero and adjusts RIFF length. Neither the parser
nor the entire emitted file has an equivalence proof. Comparisons on
selected examples give no guarantee of identical rejection behavior.

The [negative controls](evidence/controls.tsv) each change one executable
expression while keeping the model and postconditions fixed. The table
records one open return goal per change, followed by a successful build of
the restored targets. These checks help expose vacuous specifications.
They cannot establish that a model captures every format requirement.

## Trust and limitations

The trusted base includes the interpretation of WAVE, AnTT, the Rattle
compiler, proof checker and libraries, generated code, Rust toolchain,
build system, operating system and hardware. Contracts assume the supplied
values accurately describe the stream. They do not authenticate data,
limit elapsed time, establish float semantics or prove that external
reads and writes complete. The project has no independent security audit.
