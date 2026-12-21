# Issue #2 — TBS1062 setup refresh and USB session coordination

Version: 1.5.6

## Behavior

- Enabling `Use Tektronix TBS1062` starts an asynchronous front-panel setup read.
- The returned TIMEBASE, CH1 scale/position, and CH2 scale/position update the RUST_Scope controls.
- RUN, SINGLE, and `ACQUIRE ONCE FROM TBS1062` are held disabled while the setup read is pending.
- The acquisition worker also checks the pending setup receiver before opening a USBTMC session. This protects against overlapping setup and acquisition sessions even if the worker is started from another UI path.
- Duplicate setup refresh requests are rejected while one is already pending.

## Preserved behavior

- Windows 11 USBTMC/SCPI communication through the existing nusb/WinUSB path.
- Sequential CH1 + CH2 acquisition and existing SRI signed-byte waveform decoding.
- Existing display, controls, cursors, screenshots, and dark/light UI.

## Validation

Run on Windows 11:

```powershell
cargo check
cargo test
cargo run --release
```

Then connect the TBS1062, enable Tektronix mode, wait for the setup status to update, and verify RUN/SINGLE acquisition. Hardware validation requires the physical oscilloscope.
