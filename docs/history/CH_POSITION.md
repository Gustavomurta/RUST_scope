# RUST_Scope v1.5.5 — Common vertical reference for CH1 and CH2

This release keeps the validated SRI/i8 acquisition path and makes the vertical rendering rule explicit:

- CH1 and CH2 share the same plot-center reference (the same physical screen grid).
- Each channel keeps its own V/div scale.
- Each channel's TBS1062 POSITION is applied in divisions relative to that common reference.
- The relative separation between the channels is therefore the difference between their POSITION values, not two independently centered traces.

For the example setup:
- CH1: 2 V/div, POSITION +0.920 div.
- CH2: 5 V/div, POSITION -2.000 div.
- Expected relative separation: 2.920 divisions (CH2 below CH1).

The screenshot/setup annotation from v1.5.3 and the SRI signed-sample acquisition are retained.

Build on Windows 11:

```powershell
cargo check
cargo build --release
```

The build has not been run in this environment. Validate against the physical TBS1062 display after building.
