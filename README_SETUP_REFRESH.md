# RUST_Scope 1.5.6 — Refresh Tektronix setup on source activation

When `Use Tektronix TBS1062` is enabled, the application now opens a short-lived USBTMC session on a background thread and queries the instrument's current:

- `HORIZONTAL:MAIN:SCALE?` — timebase
- `CH1?` — CH1 scale and vertical position
- `CH2?` — CH2 scale and vertical position

The returned values update the corresponding RUST_Scope controls and channel offsets immediately, without requiring a waveform acquisition. The existing acquisition worker continues to refresh these values from each acquired waveform as well.

The refresh is asynchronous so the GUI is not blocked while USBTMC queries are in progress. Coupling, probe attenuation, bandwidth, and trigger settings are not yet included in this refresh.

Validation: `cargo check` could not be run in the build environment because Cargo is not installed.
