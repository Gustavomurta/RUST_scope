# RUST_Scope_V1 — Stage 4

## Dual-channel acquisition

- Dual-channel acquisition is enabled by default.
- Each acquisition cycle reads CH1 and then CH2.
- Both waveforms are sent to the UI as one message and updated together.
- `SINGLE` captures one pair; `RUN` repeats the acquisition cycle; `STOP` prevents the next cycle from starting.
- The `Acquire CH1 + CH2 (sequential)` checkbox allows single-channel operation when unchecked.

**Important:** the two channels are queried sequentially. This stage updates both traces together in the PC interface, but does not guarantee that the data belong to the same instrument acquisition record. Stage 5 adds a freeze/read/resume sequence for that purpose.

## Build and test

```powershell
cargo check
cargo run --release
```
