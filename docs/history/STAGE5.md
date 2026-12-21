# RUST_Scope_V1 — Stage 5

## Changes

- Dual-channel capture uses a single USBTMC session for CH1 and CH2.
- In dual-channel mode, the application sends `ACQUIRE:STATE STOP`, reads CH1 and CH2, then sends `ACQUIRE:STATE RUN`.
- Both channels are published to the UI together and come from the same frozen instrument acquisition.
- Before reading each channel, the driver queries `CH1?` / `CH2?` to obtain `SCALE` (V/div) and `POSITION` (divisions relative to the graticule center).
- The UI applies each channel's vertical scale and offset from those values. The PC display therefore follows the relative positions configured on the TBS1062; no artificial fixed offset is applied to either channel.
- Single-channel mode remains available and does not explicitly freeze acquisition.

## Timebase synchronization

- The driver queries `HORIZONTAL:MAIN:SCALE?` for the instrument's actual main timebase (seconds/division).
- In TBS1062 mode, the TIMEBASE control becomes a read-only instrument value. Change the horizontal scale on the oscilloscope; the PC display updates from the next acquisition.
- The local TIMEBASE slider and mouse-wheel adjustment remain available in simulator mode only.
- The horizontal axis is centered on the acquired record midpoint rather than the simulator's fixed one-second midpoint.

## Build and test

From the `Rust_scope` directory:

```powershell
cargo check
cargo test
cargo run --release
```

With the TBS1062 connected:

1. Enable both channels and select `Acquire CH1 + CH2`.
2. Set CH1 and CH2 to different vertical positions on the oscilloscope.
3. Run acquisition. The PC traces should follow the instrument's V/div and POSITION settings.
4. Change the horizontal SEC/DIV setting on the TBS1062 and acquire again. The TIMEBASE readout and displayed horizontal span should follow the instrument.

**Operating note:** in dual-channel mode, the TBS1062 is temporarily stopped while both channels are transferred, then returned to RUN. The physical display may pause briefly during transfer.

The project must be built and tested on the Windows PC with Rust and the TBS1062 connected. This environment does not provide the Rust toolchain or the instrument, so hardware compilation and validation could not be performed here.
