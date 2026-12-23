# RUST_Scope_V1 — Stage 2

This stage integrates the Tektronix TBS1062 USBTMC acquisition driver with the oscilloscope UI for single-channel waveform capture.

## Build and test

```powershell
cargo check
cargo run --release
```

Connect the TBS1062, enable the instrument acquisition source, select the physical input, and request a capture.
