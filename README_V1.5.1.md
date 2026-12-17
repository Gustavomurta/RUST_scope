# RUST_Scope v1.5.1 — TBS1062 Display Matching

## Changes
- Fixed vertical rendering in Tektronix mode: the TBS waveform preamble conversion (`(sample - YOFF) * YMULT + YZERO`) already accounts for the waveform's vertical position. The UI no longer adds the channel POSITION a second time to acquired samples.
- CH1 and CH2 retain independent V/div and POSITION values from the instrument. The axis labels continue to reflect each channel's configured position.
- Local trace dragging is disabled while using the TBS1062; vertical position should be adjusted on the instrument so the RUST_Scope display follows it.
- C/D cursors and trigger-level overlay use the acquired voltage coordinate system in Tektronix mode.
- CH1/CH2 frequency and Vpp footer readings are calculated from the acquired sample buffers in Tektronix mode. Simulator mode retains its existing simulated readings.
- Version displayed in the application updated to 1.5.1.

## Validation
The source changes were made against the supplied `main.rs` and `tek_scope.rs`. Cargo is not installed in the editing environment, so `cargo check` and a live TBS1062 test still need to be run on Windows 11.
