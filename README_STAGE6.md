# RUST_Scope_V1 — Stage 6

## Project language

- All application UI labels, status messages, acquisition diagnostics, source comments, and project documentation are in English.
- The acquisition module is named `tek_scope.rs`.

## Instrument-synchronized timebase

- The TBS1062 main timebase is queried with `HORIZONTAL:MAIN:SCALE?` during each hardware acquisition.
- The returned value is stored in each `Waveform` as `timebase_s_div` (seconds per division).
- In TBS1062 mode, the TIMEBASE control is a read-only display of the instrument's actual SEC/DIV setting. The local slider and mouse-wheel timebase adjustment are disabled in hardware mode.
- The next acquisition cycle refreshes the PC timebase after the horizontal scale is changed on the oscilloscope.
- The displayed time span is based on 10 horizontal divisions and is limited to the acquired record length.
- The horizontal axis uses the midpoint of the acquired record as its zero reference.

## Build and test

Run these commands from the `Rust_scope` project directory:

```powershell
cargo clean
cargo check
cargo test
cargo build --release
```

With the TBS1062 connected:

1. Enable `Use Tektronix TBS1062`.
2. Select `Acquire CH1 + CH2`.
3. Change SEC/DIV on the TBS1062 and start or continue acquisition.
4. Verify that the TIMEBASE readout in RUST_Scope_V1 follows the value shown on the instrument.
5. Verify that the displayed horizontal span follows the same 10-division timebase.

**Note:** the driver queries the main timebase directly from the instrument. It does not infer SEC/DIV from `XINCR` alone. The waveform sample interval remains available separately as `x_increment_s`.

The project has not been compiled or tested against the physical oscilloscope in this environment because the Rust toolchain and TBS1062 hardware are not available here. Please run the commands above on the Windows PC connected to the instrument.
