# RUST_Scope 1.5.0 – Fast Acquisition

## Changes

- The TBS1062 WinUSB/USBTMC connection is opened once at the beginning of a RUN or SINGLE task and reused for subsequent acquisitions.
- The artificial 200 ms delay between completed waveform acquisitions was removed.
- A bounded one-record channel applies backpressure so the acquisition thread does not accumulate an unbounded queue of stale waveforms when the UI is busy.
- CH1 and CH2 are still captured sequentially while the instrument is stopped, then the scope is returned to RUN. The two waveforms therefore remain part of the same frozen acquisition.
- Existing SCPI waveform transfer, IEEE 488.2 block parsing, scaling and calibration conversion are retained.

## Files changed

- `src/main.rs`: persistent session in the acquisition worker and bounded result channel.
- `src/acquisition/tek_scope.rs`: added `TekScope` session object with `connect`, `acquire_pair`, and `acquire` methods.

## Build on Windows 11

From the project directory:

```cmd
cargo check
cargo build --release
```

The executable target remains `rust_scope.exe`.

## Important validation note

This environment did not have Cargo installed, so the project could not be compiled here or tested against a physical TBS1062. Please run the commands above and then compare acquisition time on the instrument. The change removes host-side open/claim overhead and the fixed 200 ms pause; it does not guarantee a specific total acquisition rate, which also depends on the TBS1062 acquisition cycle, transfer response and UI redraw rate.
